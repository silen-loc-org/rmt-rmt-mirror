fun main() {
    val r = with(StringBuilder()) {
        append("a")
        append(1)
        toString()
    }
    println(r)
}
