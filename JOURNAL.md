# Journal

## 2026-11-24

So heyo world, this is Komado

This may end up becoming a journal of sorts, but I don't know yet. I just wanted to write something down, and this seemed like a good place to do it. Basically Komado is currently my idea for a PNG decoder that uses less than 10 KB of RAM. It's very possible, just hard... and slow.

This is probably going to eventually be more than just PNG, and become a sort of Symphonia for images but embedded friendly and efficient from the get go, but for now it's just PNG.

I think supporting metadata too is a good idea, so that's another crate.

But back to PNG

I hear you screaming at the screen, "WHY AND HOW IS THIS POSSIBLE?!?!?!?!?!?!?" Well well well, I'm insane, and I don't take no for an answer. I also have read the spec, and they've literally pointed out how to do it efficiently, but no one has done it yet. So I will.

### Challenge #1: DEFLATE's 32 KBs

So. The first challenge is that DEFLATE, the compression algorithm used in PNG, has a 32 KB sliding window. This means that to decompress a PNG file, you need to keep track of the last 32 KB of uncompressed data. This is a problem for us because we want to use less than 10 KB of RAM... I thought that was obvious by now. Well how do we lie to both the image and algorithm? Well well well that's where my "Library of Babel" comes in. Basically, since the bytes are filtered pixels, since we already drew the previous pixels, we can rebuild them, and store offsets.

If that made no sense, here's a simpler explanation:

PNG goes in, pixels come out.
The pixels that come out are modified, and we can rebuild the original pixels from them.
We can then store the offsets of the original pixels, and use those offsets to rebuild the original pixels **when we need them**.
This way, we don't need to store the original pixels in memory, and we can just store the offsets.

## Challenge Dos: remembering the filters

So to rebuild an old byte, we need to know which of the 5 filters was used to make the row (yes it varies per row, and i understand why they did it but I hate having to make it myself.)

That's a 3-bit note per row. Using some napkin math the worst case I got is a 1 pixel wide grey image. Each row would be 2 stream bytes (1 filter, 1 pixel). So, a 32 KB window would be 16384 rows. Multiply that by 3 you get 49152 bits, or 6144 bytes. Plus ~1 KB for
Huffman state. Still under 10 KB!!!!

So if someone has a skinny image and it's 1 pixel wide and that... tall, firstly i have some questions for your life choices and sanity, and secondly, I can still handle it. So that's peam!

### Challenge Trois: Adam7

I'm not sure why there are 7 of them, but Adam7 (the 7th, /silly) is a pretty smart way to interlace an image. It allows you to display a low quality version of the image WHILE it's still downloading, and then improves the quality PROGRESSIVELY as more stuff comes in.

Really smart actually, wow, but, yet again, my life suffers cause I have do it myself...

---

Tangent, but people really should develop on older hardware or FOR older hardware/weaker hardware (or embedded systems lol), because it makes you think, hey... how can I optimize this such that:

- it uses less RAM
- it doesn't unnecessarily use more resources than it needs to
- it can run on weaker hardware
- optionally it can run on embedded devices
- I'm squeezing every last bit of performance out of this, and I can do it better than the next guy WHILE making it maintainable and not a pain to work with?

Okay some of those are a bit of a thing, but the point is, if you use hardware that's weaker than your target consumer and people, you'll be forced to make it work good on WEAKER hardware, and that will make it work smoothly and just better on the target, win-win!

Rant over

---

Okay so now, back to the Seventh Adam.

Because Adam7 draws in passes, the row "above" could be like in the middle of the image, or it could be at the beginning, or at the end, and so on. We don't know. So we gotta map from stream offset to a pass, row, and canvas spot. This isn't too bad, but just painful math.

## 2026-11-24-2026-12-09

Well this took a while...

I did some reorganization and refactoring (I'm worried now /hj, the project barely started) and now the codebase is much cleaner.

Also a comment turned into a history lesson about PNG's magic bytes, so I thought I'd share it here too:

```rs
/// Why is it not just PNG? well funny you asked, here's a history lesson:
/// PNG's magic bytes are so long because the original PNG spec was written in 1995
/// and at the time, there was a lot of concern about old software that would not handle
/// binary files correctly. 
/// The first byte is 0x89, which is a non-ASCII value, to catch systems that do not support
/// 8-bit data (there were some systems that only supported 7-bit... weird XD)
/// The next three bytes are ASCII for "PNG", which is the actual magic number
/// The next two bytes are CRLF (0x0D 0x0A), which is the Windows line ender thing
/// The next byte is a control-Z (0x1A), which is used to indicate the end of a file in DOS 
/// The last byte is a line feed (0x0A), which is a line ending sequence used in Unix
```

So you may be wondering, well yes makes sense that they have magic bytes, but what are line endings got to do with it? Well, back in the day, some systems would treat files as text or binary, and if they treated a file as text, they would convert line endings to the system's native line ending. This would corrupt the file, so PNG's magic bytes were designed to catch this.

weird that they baked it in... as like. a feature of the file format, but I guess it makes sense cause it was legacy

but wouldn't the magic bytes be ruined if it's text? cause well hey so maybe?
let me actually test that brb

Oh wait nvm didn't need to test, I just realized that if the magic bytes fail, it can be instantly known that the file is corrupted.
