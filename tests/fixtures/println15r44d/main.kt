fun cInt(): Int = 3
fun cLong(): Long = 3L
fun cShort(): Short = 3
fun cByte(): Byte = 3
fun cChar(): Char = 'c'
fun cFloat(): Float = 1.5f
fun cDouble(): Double = 1.5
fun cBoolean(): Boolean = true
fun cString(): String = "s"
fun cIntN(): Int? = 3

fun pInt(p: Int) {
    println(p)
    val l = p
    println(l)
    println(cInt())
    println(3)
    println(p + 1)
}

fun pLong(p: Long) {
    println(p)
    val l = p
    println(l)
    println(cLong())
    println(3L)
    println(p + 1L)
}

fun pShort(p: Short) {
    println(p)
    val l = p
    println(l)
    println(cShort())
    println(3.toShort())
    println((p + 1).toShort())
}

fun pByte(p: Byte) {
    println(p)
    val l = p
    println(l)
    println(cByte())
    println(3.toByte())
    println((p + 1).toByte())
}

fun pChar(p: Char) {
    println(p)
    val l = p
    println(l)
    println(cChar())
    println('c')
    println(p + 1)
}

fun pFloat(p: Float) {
    println(p)
    val l = p
    println(l)
    println(cFloat())
    println(1.5f)
    println(p * 2f)
}

fun pDouble(p: Double) {
    println(p)
    val l = p
    println(l)
    println(cDouble())
    println(1.5)
    println(p * 2.0)
}

fun pBoolean(p: Boolean) {
    println(p)
    val l = p
    println(l)
    println(cBoolean())
    println(true)
    println(!p)
}

fun pString(p: String) {
    println(p)
    val l = p
    println(l)
    println(cString())
    println("s")
    println(p + "x")
}

fun pIntN(p: Int?) {
    println(p)
    val l = p
    println(l)
    println(cIntN())
    println(null as Int?)
    println(p?.plus(1))
}

fun main() {
    pInt(1)
    pLong(1L)
    pShort(1)
    pByte(1)
    pChar('a')
    pFloat(1.5f)
    pDouble(1.5)
    pBoolean(false)
    pString("p")
    pIntN(2)
}
