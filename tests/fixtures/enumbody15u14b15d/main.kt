enum class E {
    A { private val z = 5; override fun toString() = "a$z" },
    B { private val w = 3; init { println("init $w") }; override fun toString() = "b$w" },
    C
}

fun main() {
    println(E.A)
    println(E.B)
    println(E.C)
}
