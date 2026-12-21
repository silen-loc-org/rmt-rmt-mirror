data class Student(val name: String, val grade: Int, val scores: List<Int>)

fun average(xs: List<Int>): Double = if (xs.isEmpty()) 0.0 else xs.sum().toDouble() / xs.size

fun letter(avg: Double): Char = when {
    avg >= 90 -> 'A'
    avg >= 80 -> 'B'
    avg >= 70 -> 'C'
    else -> 'F'
}

fun main() {
    val students = listOf(
        Student("Ana", 10, listOf(95, 88, 92)),
        Student("Ben", 11, listOf(72, 65, 80)),
        Student("Cleo", 10, listOf(85, 91)),
        Student("Dev", 12, listOf(60, 58, 71)),
        Student("Eli", 11, emptyList()),
        Student("Fay", 12, listOf(99))
    )

    val byGrade = students.groupBy { it.grade }
    for ((grade, group) in byGrade.toSortedMap()) {
        println("grade $grade: ${group.map { it.name }}")
    }

    val byName = students.associate { it.name to average(it.scores) }
    println(byName.entries.joinToString { "${it.key}=${"%.1f".format(it.value)}" })

    val best = students.sortedBy { -average(it.scores) }.take(3)
    println("top: " + best.joinToString { it.name })

    val totalPoints = students.fold(0) { acc, s -> acc + s.scores.sum() }
    println("total points: $totalPoints")

    val letters = mutableMapOf<Char, MutableList<String>>()
    for (s in students) {
        letters.getOrPut(letter(average(s.scores))) { mutableListOf() }.add(s.name)
    }
    for ((l, names) in letters.toSortedMap()) println("$l: ${names.joinToString(", ")}")

    val filtered = students
        .filter { it.scores.isNotEmpty() }
        .map { it.name.uppercase() }
        .sortedDescending()
    println(filtered)

    val counts = students.map { it.scores.size }.distinct().sorted()
    println("score counts: $counts")
    println(students.any { it.grade == 12 }, )
    println(students.all { it.name.length == 3 })
    println(students.maxByOrNull { it.scores.maxOrNull() ?: 0 }?.name)
    val pairs = students.zip(students.drop(1)) { a, b -> "${a.name}<${b.name}" }
    println(pairs.take(2))
    println(students.partition { it.grade < 11 }.first.size)
}
