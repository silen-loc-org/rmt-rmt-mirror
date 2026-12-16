fun main() {
    val r = with(StringBuilder()) { append("a"); append(1); toString() }
    println(r)
    val n = run { val x = 3; x * x }
    println(n)
}
