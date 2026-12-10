// compareBy and thenBy chains, sortedWith and comparators over generic data classes.
data class Employee(val dept: String, val name: String, val salary: Int)

data class Pair2<A, B>(val first: A, val second: B)

@JvmInline
value class Rank(val level: Int)

fun <T, K : Comparable<K>> sortByKey(xs: List<T>, key: (T) -> K): List<T> = xs.sortedBy(key)

fun <T> sortDescending(xs: List<T>, cmp: Comparator<T>): List<T> = xs.sortedWith(cmp.reversed())

fun <T> minBy2(xs: List<T>, cmp: Comparator<in T>): T? = xs.minWithOrNull(cmp)

fun main() {
    val staff = listOf(
        Employee("ops", "Mira", 4200),
        Employee("dev", "Tomas", 5100),
        Employee("dev", "Ada", 5100),
        Employee("ops", "Bo", 3900),
        Employee("hr", "Cy", 4200),
    )
    val bySalaryThenName = staff.sortedWith(compareByDescending<Employee> { it.salary }.thenBy { it.name })
    bySalaryThenName.forEach { println(it) }
    val byDept = staff.sortedWith(compareBy<Employee>({ it.dept }, { -it.salary }))
    println(byDept.map { it.name })
    println(sortByKey(staff) { it.name.length }.map { it.name })
    println(sortByKey(listOf(Rank(3), Rank(1), Rank(2))) { it.level })
    println(sortDescending(listOf(Rank(3), Rank(1))) { a, b -> a.level.compareTo(b.level) })
    println(minBy2(staff, compareBy<Employee> { it.salary })?.name)
    println(minBy2(emptyList<Employee>(), compareBy<Employee> { it.salary }))
    println(staff.maxWithOrNull(compareBy<Employee> { it.dept }.thenByDescending { it.name })?.name)

    val pairs = listOf(Pair2(2, "b"), Pair2(1, "z"), Pair2(2, "a"))
    println(pairs.sortedWith(compareBy<Pair2<Int, String>> { it.first }.thenBy { it.second }))
    println(pairs.sortedWith(compareBy { it.second }))
    val ranks = listOf(Rank(5), Rank(-1), Rank(0))
    println(ranks.sortedWith(compareBy { it.level }))
    println(ranks.sortedBy { -it.level })
    println(ranks.minByOrNull { it.level })

    val words = listOf("delta", "Alpha", "charlie", "bravo", "echo")
    println(words.sortedWith(String.CASE_INSENSITIVE_ORDER))
    println(words.sortedWith(compareBy<String> { it.length }.thenByDescending { it }))
    println(words.sortedWith(nullsFirst(naturalOrder<String>())))
    val withNulls: List<String?> = listOf("b", null, "a")
    println(withNulls.sortedWith(nullsFirst()))
    println(withNulls.sortedWith(nullsLast(reverseOrder<String>())))

    val nums = listOf(3L, -7L, 5L)
    println(nums.sortedWith(compareBy<Long> { Math.abs(it) }))
    println(nums.sortedWith(compareBy<Long> { it }.reversed()))
    val chars = listOf('c', 'A', 'b')
    println(chars.sortedWith(compareBy<Char> { it.lowercaseChar() }))
    val bools = listOf(true, false, true)
    println(bools.sortedWith(compareBy<Boolean> { it }))
    val doubles = listOf(2.5, -0.0, 0.0)
    println(doubles.sorted())
    println(doubles.sortedWith(compareBy { it }).last())
    val byLen = staff.groupBy { it.dept }.mapValues { (_, v) -> v.sortedBy { it.name }.map { it.name } }
    println(byLen)
    val ordered = staff.sortedWith(compareBy<Employee>({ it.dept.length }, { it.dept }, { it.name }))
    println(ordered.last())
    println(staff.map { it.salary }.toSortedSet().toList())
}
