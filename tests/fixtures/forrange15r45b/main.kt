// `step` with a non-constant step on `..` (row 15r45b): kotlinc checks the step (`IllegalArgumentException` for a
// step of 0 or less) and takes the last with `getProgressionLastElement`. Constant first, local last and local step
// (probes t1, t2, kotlinc output). A non-constant first or last is not lowered yet (row 15r45b).
fun stepVariable(n: Int, s: Int) {
    for (i in 0..n step s) print(i)
}

fun stepWithText(n: Int, s: Int) {
    print("x")
    for (i in 2..n step s) print(i)
}

fun stepSum(n: Int, s: Int): Int {
    var t = 0
    for (i in 0..n step s) t += i
    return t
}

fun stepBreak(n: Int, s: Int) {
    for (i in 0..n step s) {
        if (i > 5) break
        print(i)
    }
}

fun main() {
    stepVariable(5, 2)
    println()
    stepWithText(9, 3)
    println()
    println(stepSum(10, 4))
    stepBreak(9, 2)
    println()
    stepVariable(5, 1)
    println()
}
