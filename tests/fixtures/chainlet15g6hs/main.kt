fun c(s: String?): String = s?.let { it + "a" }?.let { it + "b" } ?: "x"

fun main() {
    println(c("q"))
}
