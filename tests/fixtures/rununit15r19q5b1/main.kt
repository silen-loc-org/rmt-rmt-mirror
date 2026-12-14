fun main() {
    val r = run { Unit }
    println(r)
    val n = run { 2 }
    println(n)
    val p = run { println(2) }
    println(p)
}
