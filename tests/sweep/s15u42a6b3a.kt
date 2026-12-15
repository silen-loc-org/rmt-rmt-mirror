abstract class A : Number()

class B(val v: Int) : A() {
    override fun toInt(): Int = v
    override fun toLong(): Long = v.toLong()
    override fun toFloat(): Float = v.toFloat()
    override fun toDouble(): Double = v.toDouble()
    override fun toByte(): Byte = v.toByte()
    override fun toShort(): Short = v.toShort()
    override fun toChar(): Char = 'c'
}

abstract class D : Number() {
    override fun toInt(): Int = 1
}

class E : D() {
    override fun toLong(): Long = 2L
    override fun toFloat(): Float = 2f
    override fun toDouble(): Double = 2.0
    override fun toByte(): Byte = 2
    override fun toShort(): Short = 2
}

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
    val b = B(3)
    println(b.toInt())
    println(b.toLong())
    println(b.toDouble())
    println(b.toShort())
    println(E().toInt())
    println(E().toLong())
    println(E().toByte())
    println(D::class.java.superclass.name)
}
