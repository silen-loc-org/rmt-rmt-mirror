data class Employee(val name: String, val dept: String, val salary: Int, val years: Int)

fun staff(): List<Employee> = listOf(
    Employee("Ana", "eng", 120, 5),
    Employee("Ben", "ops", 90, 2),
    Employee("Cleo", "eng", 135, 9),
    Employee("Dev", "sales", 80, 1),
    Employee("Eli", "ops", 95, 7),
    Employee("Fay", "eng", 120, 3),
    Employee("Gus", "sales", 88, 4)
)

fun main() {
    val people = staff()

    val byDept = people.groupBy { it.dept }
    for ((dept, list) in byDept) {
        println("$dept: ${list.map { it.name }} total=${list.sumOf { it.salary }}")
    }

    val initials = people.associate { it.name.take(1) to it.years }
    println(initials)
    val byName = people.associateBy { it.name }
    println(byName["Cleo"]?.salary)
    println(byName["Zed"]?.salary ?: -1)

    val sorted = people.sortedWith(
        compareByDescending<Employee> { it.salary }.thenBy { it.years }.thenBy { it.name }
    )
    println(sorted.map { "${it.name}:${it.salary}" })
    println(people.sortedBy { it.dept }.map { it.name })

    val windows = people.map { it.salary }.windowed(3)
    println(windows)
    println(people.map { it.years }.windowed(2, step = 2, partialWindows = true) { it.sum() })

    val chunks = people.chunked(3) { chunk -> chunk.joinToString("/") { it.name.first().toString() } }
    println(chunks)

    val zipped = people.zip(people.drop(1)) { a, b -> if (a.salary >= b.salary) a.name else b.name }
    println(zipped)
    println(people.map { it.years }.zipWithNext { a, b -> b - a })

    val running = people.runningFold(0) { acc, e -> acc + e.years }
    println(running)
    println(people.fold(mutableMapOf<String, Int>()) { m, e ->
        m[e.dept] = (m[e.dept] ?: 0) + 1
        m
    })

    val (senior, junior) = people.partition { it.years >= 4 }
    println("senior=${senior.size} junior=${junior.size}")
    val top = people.maxByOrNull { it.salary }
    val (n, d, s, y) = top!!
    println("$n $d $s $y")

    println(people.groupingBy { it.dept }.fold(0) { acc, e -> acc + e.years })
    println(people.filter { it.dept == "ops" }.map { it.salary }.average())
    println(people.count { it.salary > 100 } to people.any { it.years > 8 })
    println(people.flatMap { listOf(it.name.first(), it.name.last()) }.distinct().joinToString(""))
    println(people.takeWhile { it.dept == "eng" }.map { it.name })
    println(people.dropLastWhile { it.years < 5 }.map { it.name })
    println(people.mapIndexedNotNull { i, e -> if (i % 3 == 0) e.name.uppercase() else null })
    println(people.minWithOrNull(compareBy<Employee>({ it.dept }, { -it.salary }))?.name)
    println(listOf(3, 1, 2).sortedDescending().zip(listOf("c", "a", "b")).toMap())
}
