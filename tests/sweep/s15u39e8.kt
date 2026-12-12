// Value classes over the other JVM primitives: Double, Float, Char, Boolean, Short, Byte. Members, the boxed
// toString/hashCode/equals, and `==` of two values (a Double NaN is equal to itself, a -0.0 is not 0.0).
@JvmInline
value class Gauge(val level: Double) {
    fun doubled(): Double = level * 2
    fun above(o: Gauge): Boolean = level > o.level
}

@JvmInline
value class Speed(val kmh: Float) {
    fun slower(by: Float): Speed = Speed(kmh - by)
}

@JvmInline
value class Key(val code: Char) {
    fun next(): Key = Key(code + 1)
}

@JvmInline
value class Switch(val on: Boolean) {
    fun flipped(): Switch = Switch(!on)
}

@JvmInline
value class Tag(val id: Short) {
    fun wider(): Int = id * 10
}

@JvmInline
value class Octet(val raw: Byte) {
    fun negative(): Boolean = raw < 0
}

fun main() {
    val g = Gauge(Gauge(1.5).doubled())
    println(g.level)
    println(g.above(Gauge(2.0)))
    val gb: Any = g
    println(gb)
    println(gb.hashCode())
    println(gb == Gauge(3.0))
    println(gb.equals(Gauge(0.0)))
    println(Gauge(Double.NaN) == Gauge(Double.NaN))
    println(Gauge(0.0) == Gauge(-0.0))

    val s = Speed(90.5f).slower(0.5f)
    val sb: Any = s
    println(sb)
    println(sb.hashCode())
    println(s == Speed(90.0f))
    println(Speed(Float.NaN) == Speed(Float.NaN))

    val k = Key('a').next()
    val kb: Any = k
    println(kb)
    println(kb.hashCode())
    println(kb == Key('b'))
    println(kb.equals(Key('c')))

    val w = Switch(true).flipped()
    val wb: Any = w
    println(wb)
    println(wb.hashCode())
    println(wb == Switch(false))
    if (w == Switch(false)) println("off") else println("on")

    val t = Tag(7)
    val tb: Any = t
    println(tb)
    println(tb.hashCode())
    println(t.wider())
    println(tb == Tag(7))

    val o = Octet(-4)
    val ob: Any = o
    println(ob)
    println(ob.hashCode())
    println(o.negative())
    println(ob.equals(Octet(4)))
}
