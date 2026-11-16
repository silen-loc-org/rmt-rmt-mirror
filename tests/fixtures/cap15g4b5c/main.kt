fun String.foo(): Any = object : Any() {
    override fun toString(): String = this@foo + "x"
}

fun String.bar(): () -> String = { this@bar + "y" }

fun main() {
    println("a".foo())
    println("b".bar()())
}
