fun main() {
    val s = StringBuilder().apply { append("a"); append(1) }.toString()
    val k = 5
    println(s + k)
    val e = StringBuilder().apply { append("b") }
    println(e.length)
}
