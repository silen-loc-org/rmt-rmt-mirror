enum class E(@JvmField val code: Int) {
    A(1), B(2);

    @JvmField var tag = 0
}

fun main() {
    println(E.A.code)
    E.B.tag = 3
    println(E.B.tag)
}
