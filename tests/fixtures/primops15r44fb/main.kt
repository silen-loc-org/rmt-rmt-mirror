fun bi(i: Int, j: Int, l: Long, m: Long): Long {
    val a = i and j
    val b = i or 3
    val c = i xor j
    val d = i shl 2
    val e = i shr 1
    val f = i ushr 1
    val g = i.inv()
    val h = l and m
    val k = l or 1L
    val n = l xor m
    val o = l shl 2
    val p = l shr 1
    val q = l ushr 1
    val r = l.inv()
    println(a); println(b); println(c); println(d); println(e); println(f); println(g)
    println(h); println(k); println(n); println(o); println(p); println(q); println(r)
    return h
}
fun mainBits() {
    println(bi(1, 2, 3L, 4L))
}

fun id(s: Short, c: Char, b: Byte, i: Int): Int {
    val x = s.inc()
    val y = c.inc()
    val z = b.dec()
    val w = i.inc()
    println(x); println(y); println(z); println(w)
    return w
}
fun mainIncdec() {
    println(id(1, 'c', 2, 3))
}

fun cv(i: Int, l: Long, f: Float, d: Double, s: Short, b: Byte, c: Char) {
    println(s.toInt())
    println(b.toShort())
    println(i.toChar())
    println(c.toShort())
    println(c.toByte())
    println(f.toInt())
    println(d.toInt().toShort())
    println(s.toLong())
    println(s.toFloat())
    println(c.toInt())
    println(l.toInt().toChar())
    println(b.toDouble())
}
fun mainConv() {
    cv(1, 2L, 3f, 4.0, 5, 6, 'c')
}

fun cmpS(s: Short, t: Short): Boolean {
    val a = s < 2
    if (s < t) println("lt")
    val e = s == t
    println(s.compareTo(t))
    return a && e
}
fun cmpB(b: Byte, t: Byte): Boolean {
    val a = b >= 2
    if (b == t) println("eq")
    println(b.compareTo(t))
    return a
}
fun cmpC(c: Char, d: Char): Boolean {
    val a = c < 'x'
    if (c != d) println("ne")
    println(c.compareTo(d))
    return a
}
fun cmpF(f: Float, g: Float): Boolean {
    val a = f < 1.5f
    if (f >= g) println("ge")
    println(f.compareTo(g))
    return a
}
fun mainCmp() {
    println(cmpS(1, 2))
    println(cmpB(1, 2))
    println(cmpC('a', 'b'))
    println(cmpF(1.5f, 2f))
}

fun mx(s: Short, b: Byte, i: Int, l: Long, d: Double, f: Float, c: Char): Long {
    val x = s + 1L
    val y = b * 2.0
    val z = i + s
    val w = l - b
    val v = c.code
    val u = c - 'a'
    val t = c + i
    val q = f % 2f
    val r = -f
    val p = -s
    val o = -b
    println(y)
    println(z)
    println(u)
    println(t)
    println(q)
    println(r)
    println(p)
    println(o)
    println(v)
    println(d + s)
    println(f + i)
    return x + w
}
fun mainMixed() {
    println(mx(1, 2, 3, 4L, 5.0, 6f, 'c'))
}

fun main() {
    mainBits()
    mainIncdec()
    mainConv()
    mainCmp()
    mainMixed()
}
