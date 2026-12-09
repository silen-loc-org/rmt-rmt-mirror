data class Emp(val name: String, val dept: String, val sal: Int)

fun main() {
    val es = listOf(Emp("a", "x", 3), Emp("b", "y", 5), Emp("c", "x", 4), Emp("d", "y", 5))
    println(es.sortedWith(compareBy<Emp> { it.dept }.thenBy { it.name }).map { it.name })
    println(es.sortedWith(compareBy<Emp> { it.dept }.thenByDescending { it.sal }).map { it.name })
    println(es.sortedWith(compareByDescending<Emp> { it.sal }.thenBy { it.name }).map { it.name })
    println(es.sortedWith(compareBy<Emp> { it.dept }.thenByDescending { it.sal }.thenBy { it.name }).map { it.name })
}
