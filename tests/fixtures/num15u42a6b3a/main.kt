class N(val v: Int) : Number() {
    override fun toInt(): Int = v
    override fun toLong(): Long = v.toLong()
    override fun toFloat(): Float = v.toFloat()
    override fun toDouble(): Double = v.toDouble()
    override fun toByte(): Byte = v.toByte()
    override fun toShort(): Short = v.toShort()
}

fun main() {
    val n = N(42)
    println(n.toInt())
    println(n.toLong())
    println(n.toDouble())
    println(n.toFloat())
    println(n.toByte())
    println(n.toShort())
    val m: Number = n
    println(m.toInt())
    println(m.toDouble())
}
