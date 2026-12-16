data class Employee(val name: String, val dept: String, val hours: Int, val rate: Int, val grade: Int = 1)

fun main() {
    val staff = listOf(
        Employee("mara", "eng", 45, 30),
        Employee("ida", "eng", 38, 28, 3),
    )
    val (dept, members) = staff.groupBy { it.dept }.entries.first()
    println("$dept ${members.map { it.name }}")
    println(staff.map { it.component5() }.distinct())
    println(staff.sumOf { it.hours } / staff.size)
}
