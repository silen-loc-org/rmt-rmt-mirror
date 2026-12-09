fun a1(s: Short, l: Long): Long = s + l
fun a2(s: Short, d: Double): Double = s * d
fun a3(i: Int, s: Short): Int = i + s
fun a4(b: Byte, i: Int): Int = b - i
fun a5(c: Char, i: Int): Char = c + i
fun a6(l: Long, b: Byte): Long = l * b
fun a7(i: Int, l: Long): Long = i + l
fun a8(d: Double, f: Float): Double = d - f
fun a9(s: Short, t: Short): Int = s.compareTo(t)
fun b1(i: Int, s: Short): Boolean = i < s
fun b2(l: Long, s: Short): Boolean = l == s.toLong()
fun b3(s: Short): Int = -s
fun b4(b: Byte): Int = -b
fun b5(f: Float): Float = -f
fun b6(i: Int): Int = i.inv()
fun b7(l: Long): Long = l.inv()
fun b8(i: Int, j: Short): Int = i.compareTo(j)
fun b9(c: Char, d: Char): Int = c.compareTo(d)
fun c1(f: Float, g: Float): Int = f.compareTo(g)
fun c2(l: Long, m: Long): Int = l.compareTo(m)
fun c3(x: Float): Float = x % 2f
fun c4(s: Short): Int = s.toInt() + 1
fun c5(c: Char): Int = c.code - 'a'.code
fun c6(i: Int, l: Long): Int = i.compareTo(l.toInt())
fun c7(s: Short, b: Byte): Short = s.inc()
fun c8(b: Byte): Byte = b.dec()
fun c9(c: Char): Char = c.inc()
fun d1(d: Double, i: Int): Boolean = d > i
fun d2(s: Short, i: Int): Int = s.plus(i)
fun d3(c: Char, s: Short): Char = c.plus(s.toInt())
fun mainMix2() {
    println(a1(1, 2L)); println(a2(1, 2.0)); println(a3(1, 2)); println(a4(1, 2))
    println(a5('a', 1)); println(a6(1L, 2)); println(a7(1, 2L)); println(a8(1.0, 2f))
    println(a9(1, 2)); println(b1(1, 2)); println(b2(1L, 2)); println(b3(1)); println(b4(1))
    println(b5(1f)); println(b6(1)); println(b7(1L)); println(b8(1, 2)); println(b9('a', 'b'))
    println(c1(1f, 2f)); println(c2(1L, 2L)); println(c3(3f)); println(c4(1)); println(c5('b'))
    println(c6(1, 2L)); println(c7(1, 2)); println(c8(1)); println(c9('a')); println(d1(1.0, 2))
    println(d2(1, 2)); println(d3('a', 2))
}

fun e1(i: Int): Int = i.inc()
fun e2(l: Long): Long = l.inc()
fun e3(d: Double): Double = d.dec()
fun e4(f: Float): Float = f.inc()
fun e5(l: Long): Long = -l
fun e6(d: Double): Double = -d
fun e7(c: Char): Char = c.dec()
fun e8(s: Short): Short = s.dec()
fun e9(i: Int, l: Long): Int = i.compareTo(l.toInt())
fun f1(f: Float, i: Int): Boolean = f < i
fun f2(d: Double, i: Int): Boolean = d > i
fun f3(l: Long, i: Int): Int = l.compareTo(i)
fun f4(i: Int, l: Long): Long = i * l
fun f5(i: Int, d: Double): Double = i + d
fun f6(i: Int, f: Float): Float = i - f
fun f7(c: Char): Int = c.code
fun f8(s: Short, t: Byte): Int = s.compareTo(t)
fun f9(s: Short): Long = s.toLong() * 2L
fun g1(d: Double, s: Short): Double = d / s
fun g2(i: Int, c: Char): Int = i + c.code
fun mainMix3() {
    println(e1(1)); println(e2(1L)); println(e3(1.0)); println(e4(1f)); println(e5(1L)); println(e6(1.0))
    println(e7('a')); println(e8(1)); println(e9(1, 2L)); println(f1(1f, 2)); println(f2(1.0, 2))
    println(f3(1L, 2)); println(f4(1, 2L)); println(f5(1, 2.0)); println(f6(1, 2f)); println(f7('a'))
    println(f8(1, 2)); println(f9(1)); println(g1(1.0, 2)); println(g2(1, 'a'))
}

fun h1(d: Double): Double = d * 2
fun h2(f: Float): Float = f.dec()
fun h3(l: Long): Long = l.dec()
fun h4(d: Double): Double = d.inc()
fun h5(i: Int): Int = i.dec()
fun h6(s: Short, l: Long): Long = s - l
fun h8(i: Int, s: Short): Int = i.compareTo(s)
fun h9(f: Float, g: Float): Boolean = f == g
fun mainMix4() {
    println(h1(1.0)); println(h2(1f)); println(h3(1L)); println(h4(1.0)); println(h5(1))
    println(h6(1, 2L)); println(h8(1, 2)); println(h9(1f, 2f))
}

fun r1(d: Double, e: Double): Int = d.compareTo(e)
fun r2(s: Short): String = s.toString()
fun r8(f: Float): Int = f.compareTo(1)
fun r11(d: Double, i: Int): Int = d.compareTo(i)
fun r12(b: Byte, c: Byte): Int = b.compareTo(c)
fun r13(s: Short): Byte = (-s).toByte()
fun mainRem2() { println(r1(1.0, 2.0)); println(r2(1)); println(r8(1f)); println(r11(1.0, 2)); println(r12(1, 2)) }

fun main() {
    mainMix2()
    mainMix3()
    mainMix4()
    mainRem2()
}
