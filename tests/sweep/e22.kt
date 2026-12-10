// A payroll run: data classes with copy and componentN, destructuring in for loops and lambdas, a Map
// of department totals, sorted with sortedWith and thenByDescending, and a sealed pay rule hierarchy.
data class Employee(val name: String, val dept: String, val hours: Int, val rate: Int, val grade: Int = 1)

data class Slip(val name: String, val gross: Int, val net: Int)

sealed class PayRule {
    abstract fun gross(e: Employee): Int

    object Hourly : PayRule() {
        override fun gross(e: Employee): Int {
            val regular = minOf(e.hours, 40)
            val overtime = maxOf(e.hours - 40, 0)
            return regular * e.rate + overtime * e.rate * 3 / 2
        }
    }

    data class Salary(val monthly: Int) : PayRule() {
        override fun gross(e: Employee): Int = monthly + e.grade * 100
    }
}

fun ruleFor(e: Employee): PayRule = if (e.dept == "ops") PayRule.Salary(2000) else PayRule.Hourly

fun tax(gross: Int): Int = when {
    gross > 2500 -> gross * 30 / 100
    gross > 1000 -> gross * 20 / 100
    else -> gross * 10 / 100
}

fun payAll(staff: List<Employee>): List<Slip> =
    staff.map { e ->
        val gross = ruleFor(e).gross(e)
        Slip(e.name, gross, gross - tax(gross))
    }

fun main() {
    val staff = listOf(
        Employee("mara", "eng", 45, 30),
        Employee("tom", "ops", 0, 0, grade = 2),
        Employee("ida", "eng", 38, 28, 3),
        Employee("jo", "sales", 40, 22),
        Employee("kit", "ops", 0, 0),
    )
    val slips = payAll(staff)
    for (slip in slips) {
        val (name, gross, net) = slip
        println("$name gross=$gross net=$net")
    }
    val (first, second) = staff.take(2)
    println(first.copy(rate = 35).rate + second.grade)
    val byDept = LinkedHashMap<String, Int>()
    for ((e, slip) in staff.zip(slips)) {
        byDept[e.dept] = (byDept[e.dept] ?: 0) + slip.net
    }
    println(byDept)
    val ranked = slips.sortedWith(compareByDescending<Slip> { it.gross }.thenBy { it.name })
    println(ranked.map { it.name })
    val top = staff.sortedWith(compareByDescending<Employee> { it.hours }.thenByDescending { it.rate }).first()
    println(top)
    val (dept, members) = staff.groupBy { it.dept }.entries.first()
    println("$dept ${members.map { it.name }}")
    println(staff.map { it.component5() }.distinct())
    println(staff.sumOf { it.hours } / staff.size)
    println(PayRule.Hourly.gross(Employee("x", "y", 50, 10)))
    println(PayRule.Salary(1).gross(Employee("z", "y", 0, 0, 4)))
    println(PayRule.Hourly == PayRule.Hourly)
    println(PayRule.Salary(5) == PayRule.Salary(5))
    val empty = staff.filter { it.hours > 100 }
    println(empty.isEmpty() to empty.maxByOrNull { it.hours }?.name)
}
