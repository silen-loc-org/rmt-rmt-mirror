fun w(sb: StringBuilder): String = with(sb) {
    append("x")
    toString()
}

fun main() {
    println(w(StringBuilder("y")))
}
