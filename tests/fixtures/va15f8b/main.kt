fun join(sep: String, vararg parts: String) {
    println(sep)
}

fun main() {
    join("-", "a", "b", "c")
    join("+")
}
