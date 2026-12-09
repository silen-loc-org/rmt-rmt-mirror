// A reversed progression whose bound is not a local or a constant: the bound is stored in a temporary before the
// counter (`(g()..n).reversed()`), or the counter is the non-stable first element (`(n downTo g()).reversed()`).
fun reversedCallLast(g: () -> Int, n: Int): Int {
    var t = 0
    for (i in (g()..n).reversed()) {
        if (i == 2) continue
        t += i
    }
    return t
}

fun reversedCallFirst(g: () -> Int, n: Int): Int {
    var t = 0
    for (i in (n downTo g()).reversed()) t += i
    return t
}

fun reversedCallBreak(g: () -> Int, n: Int) {
    for (i in (g()..n).reversed()) {
        if (i < 3) break
        print(i)
    }
    println()
}

fun main() {
    println(reversedCallLast({ 1 }, 4))
    println(reversedCallLast({ 5 }, 4))
    println(reversedCallFirst({ 1 }, 4))
    println(reversedCallFirst({ 6 }, 4))
    reversedCallBreak({ 0 }, 6)
}
