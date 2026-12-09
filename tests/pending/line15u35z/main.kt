// An expression body whose call follows an inline expansion (`sumOf`): kotlinc marks the line of
// `xs.size` again (`line 1` at its receiver load). Pending: the rule for a call after an expansion is not
// derived yet.
fun total(xs: List<Double>): Double = xs.sumOf { it * 2 } / xs.size

fun main() {
    println(total(listOf(1.0, 2.0)))
}
