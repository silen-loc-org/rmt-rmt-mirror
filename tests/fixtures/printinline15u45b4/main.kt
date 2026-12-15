fun f1(a: Int) {
    println(Char(a))
}

fun f2(b: Byte) {
    println(b.toUByte())
}

fun f3(a: Int) {
    val x = a + 1
    println(Char(x))
}

fun main() {
    f1(66)
    f2(3)
    f3(1)
}
