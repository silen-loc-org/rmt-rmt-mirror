fun retAny(c: Boolean): Any = if (c) 1 else 2.0

fun main() {
    println(retAny(true))
    println(retAny(false))
}
