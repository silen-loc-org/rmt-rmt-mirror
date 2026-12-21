fun main() {
    var n = 0
    val f = compareBy<String> { n += 1; "z" + it }
    println(listOf("b", "a", "c").sortedWith(f))
    println(n)
}
