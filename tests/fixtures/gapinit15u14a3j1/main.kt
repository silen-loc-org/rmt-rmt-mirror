fun main() {
    val r = with(StringBuilder()) { append("a"); 1 }
    val k = 5
    println(r + k)
    println(with("abc") { length })
    val t = "x".let { it.length + 1 }
    val u = 7
    println(t + u)
}
