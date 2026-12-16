fun main() {
    val r = with(StringBuilder()) { append("a"); append(1); toString() }
    println(r)
    val n = run { val x = 3; x * x }
    println(n)
    val l = mutableListOf(1).also { it.add(2) }
    println(l)
}
