tailrec fun constDefault(a: Int, b: Int = 5): Int = if (a == 0) b else constDefault(a - 1)

tailrec fun middle(a: Int = 7, b: Int): Int = if (b == 0) a else middle(b = b - 1)

tailrec fun threeArgs(a: Int, b: Int, c: Int = a + b): Int = if (a == 0) c else threeArgs(b, a - 1)

tailrec fun strDefault(n: Int, s: String = "x"): String = if (n == 0) s else strDefault(n - 1)

tailrec fun withDefault(a: Int, b: Int = a * 2): Int = if (a == 0) b else withDefault(a - 1)

tailrec fun two(a: Int, b: Int): Int = if (a == 0) b else two(a - 1, b + a)

tailrec fun twoConsts(a: Int, b: Int = 1, c: Int = 2): Int = if (a == 0) b + c else twoConsts(a - 1)

tailrec fun reordered(a: Int, b: Int = 3, c: Int): Int = if (a == 0) c else reordered(a - 1, c = a + b)

tailrec fun onlyDefault(n: Int = 4): Int = if (n == 0) 0 else onlyDefault(n = 0)

tailrec fun dflt(n: Int = 4): Int = if (n == 0) 0 else dflt()

fun main() {
    println(constDefault(2))
    println(middle(b = 2))
    println(threeArgs(2, 3))
    println(strDefault(2))
    println(withDefault(3))
    println(two(3, 0))
    println(twoConsts(2))
    println(reordered(2, c = 9))
    println(onlyDefault())
    println(dflt())
}
