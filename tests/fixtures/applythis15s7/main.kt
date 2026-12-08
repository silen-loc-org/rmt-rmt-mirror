class A {
    fun f() = apply { println("a") }
    fun g(): A = apply { println("b") }
    fun h(): Any = apply { println("c") }
}
fun make() = object {
    fun f() = apply { println("a") }
}
