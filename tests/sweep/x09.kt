data class Emp(val name: String, val dept: String, val sal: Int)
fun main() { val es = listOf(Emp("a", "x", 3), Emp("b", "y", 5), Emp("c", "x", 4)); val byDept = es.groupBy { it.dept }.mapValues { (_, v) -> v.sumOf { it.sal } }; println(byDept); println(es.sortedWith(compareBy<Emp> { it.dept }.thenByDescending { it.sal }).map { it.name }) }
