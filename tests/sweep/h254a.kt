data class Employee(val name: String, val dept: String, val age: Int, val salary: Long)

class Ranked<T>(val item: T, val rank: Int) {
    override fun toString(): String = "#$rank($item)"
}

fun <T> rankBy(items: List<T>, cmp: Comparator<in T>): List<Ranked<T>> {
    val sorted = items.sortedWith(cmp)
    val out = ArrayList<Ranked<T>>()
    var rank = 0
    var prev: T? = null
    var idx = 0
    for (x in sorted) {
        idx++
        val p = prev
        if (p == null || cmp.compare(p, x) != 0) rank = idx
        out += Ranked(x, rank)
        prev = x
    }
    return out
}

fun <T : Comparable<T>> bestPair(xs: List<Pair<T, T>>): Pair<T, T>? =
    xs.maxWithOrNull(compareBy<Pair<T, T>> { it.first }.thenBy { it.second })

fun <T> sortWithTrail(xs: List<T>, cmp: Comparator<T>, trail: MutableList<String>): List<T> {
    var comparisons = 0
    val wrapped = Comparator<T> { a, b ->
        comparisons++
        cmp.compare(a, b)
    }
    val out = xs.sortedWith(wrapped)
    trail += "sorted ${xs.size} items in $comparisons compares"
    return out
}

fun topByDept(staff: List<Employee>): Map<String, Employee> {
    val result = LinkedHashMap<String, Employee>()
    val order = compareByDescending<Employee> { it.salary }.thenBy { it.age }.thenBy { it.name }
    for (e in staff.sortedWith(compareBy<Employee> { it.dept }.then(order))) {
        result.putIfAbsent(e.dept, e)
    }
    return result
}

fun main() {
    val staff = listOf(
        Employee("Ada", "eng", 36, 150_000),
        Employee("Bob", "ops", 45, 98_000),
        Employee("Cy", "eng", 29, 150_000),
        Employee("Dee", "sales", 51, 72_500),
        Employee("Eve", "ops", 33, 98_000),
        Employee("Fay", "eng", 41, 131_000),
        Employee("Gus", "sales", 27, 72_500),
        Employee("Hal", "hr", 60, 64_000),
    )

    val byDeptThenSalary = compareBy<Employee> { it.dept }
        .thenByDescending { it.salary }
        .thenBy { it.name }
    println(staff.sortedWith(byDeptThenSalary).joinToString { "${it.dept}:${it.name}" })

    val ranked = rankBy(staff, compareByDescending<Employee> { it.salary / 10_000 }.thenBy { it.age })
    for (r in ranked) {
        println("${r.rank.toString().padStart(2)} ${r.item.name.padEnd(5)}|${r.item.salary}")
    }

    val byAgeBucket = staff.sortedWith(
        compareBy<Employee>({ it.age / 10 }, { it.dept }).thenByDescending { it.name.length }
    )
    println(byAgeBucket.map { it.name })

    val trail = mutableListOf<String>()
    val sortedNames = sortWithTrail(staff, compareBy { it.name.reversed() }, trail)
    println(sortedNames.map { it.name })
    println(trail)

    val tops = topByDept(staff)
    for ((dept, e) in tops) println("$dept -> ${e.name} (${e.salary})")

    val pairs = listOf(3 to 9, 3 to 2, 1 to 8, 7 to 1)
    println(bestPair(pairs))
    println(bestPair(emptyList<Pair<Int, Int>>()))

    val nested = listOf(
        Pair("k", 2) to listOf(1, 2),
        Pair("k", 2) to listOf(9),
        Pair("a", 5) to emptyList(),
    )
    val sortedNested = nested.sortedWith(
        compareBy<Pair<Pair<String, Int>, List<Int>>> { it.first.first }
            .thenByDescending { it.first.second }
            .thenByDescending { it.second.size }
    )
    println(sortedNested.map { it.first.first + it.first.second + it.second.size })

    val maxAge = staff.maxWithOrNull(compareBy<Employee> { it.age }.thenBy { it.name })
    val minSal = staff.minWithOrNull(compareBy<Employee> { it.salary }.thenByDescending { it.name })
    println("oldest=${maxAge?.name} lowest=${minSal?.name}")

    val windows = staff.windowed(3, 2) { w ->
        w.sortedWith(compareByDescending<Employee> { it.age }).first().name
    }
    println(windows)
}
