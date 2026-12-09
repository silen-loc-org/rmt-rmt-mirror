data class Emp(val name: String, val dept: String, val sal: Int)

fun main() {
    val es = listOf(Emp("a", "x", 3), Emp("b", "y", 5), Emp("c", "x", 4), Emp("d", "y", 5))
    println(es.sortedWith(compareBy<Emp> { it.dept }.thenComparator { a, b -> a.sal.compareTo(b.sal) }).map { it.name })
    println(es.sortedWith(compareBy<Emp> { it.dept }.thenComparator { a, b -> b.name.compareTo(a.name) }).map { it.name })
}
