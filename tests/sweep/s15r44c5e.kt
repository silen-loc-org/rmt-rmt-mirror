// `if` without `else` whose branch is an inline call of a lambda ending in an increment or decrement, with a
// `!` condition, in a loop, and next to a `when`. Run on the JVM with -Xverify:all.
var counter = 0

fun incIf(b: Boolean): Int {
    var x = 0
    if (b) run { x++ }
    return x
}

fun decIfNot(b: Boolean): Int {
    var x = 5
    if (!b) run { x-- }
    return x
}

fun twoIfs(b: Boolean): Int {
    var x = 0
    if (b) run { x++ }
    if (!b) run { x-- }
    return x
}

fun loopIf(n: Int): Int {
    var x = 0
    var i = 0
    while (i < n) {
        if (i % 2 == 0) run { x++ }
        i++
    }
    return x
}

fun mixed(n: Int): Int {
    var x = 10
    if (n > 0) run { x++ }
    when (n) { 1 -> run { x++ }; else -> run { x-- } }
    return x
}

fun main() {
    println(incIf(true))
    println(incIf(false))
    println(decIfNot(true))
    println(decIfNot(false))
    println(twoIfs(true))
    println(twoIfs(false))
    println(loopIf(5))
    println(mixed(1))
    println(mixed(2))
    counter += 1
    println(counter)
}
