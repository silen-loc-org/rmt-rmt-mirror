tailrec fun lng(n: Int, acc: Long): Long = if (n == 0) acc else lng(n - 1, 0)

tailrec fun twoC(a: Int, b: Int): Int = if (a == 0) b else twoC(a - 1, 0)

tailrec fun short(n: Int, s: Short): Short = if (n == 0) s else short(n - 1, 3)

tailrec fun byteP(n: Int, c: Byte): Int = if (n == 0) c.toInt() else byteP(n - 1, 7)

tailrec fun constFirst(n: Int, b: Int): Int = if (n == 0) b else constFirst(0, n - 1)

tailrec fun allc(a: Int, b: Int): Int = if (a == 0) b else allc(0, 1)

tailrec fun mid(a: Int, b: Int, c: Int): Int = if (a == 0) c else mid(a - 1, 0, b - 1)

tailrec fun d1(a: Int, b: Int = a * 2, c: Int = b + 1): Int = if (a == 0) c else d1(a - 1)

tailrec fun d2(a: Int, b: Int = a * 2, c: Int = 5): Int = if (a == 0) b + c else d2(a - 1)

tailrec fun d3(a: Int, b: Int = a * 2): Int = if (a == 0) b else d3(a - 1)

tailrec fun d4(a: Int, b: Int = 5, c: Int = 6): Int = if (a == 0) b + c else d4(a - 1)

tailrec fun e3(a: Int, b: Int = a * 2, c: Int = 5): Int = if (a == 0) b + c else e3(a - 1, 4)

tailrec fun e4(a: Int, b: Int = a * 2): Int = if (a == 0) b else e4(a - 1, a)

tailrec fun e5(a: Int, b: Int, c: Int = a + b): Int = if (a == 0) c else e5(b, a - 1)

fun main() {
    println(lng(2, 5L))
    println(twoC(3, 4))
    println(short(2, 1))
    println(byteP(2, 1))
    println(constFirst(2, 1))
    println(allc(2, 1))
    println(mid(2, 1, 1))
    println(d1(3))
    println(d2(3))
    println(d3(3))
    println(d4(3))
    println(e3(3))
    println(e4(3))
    println(e5(3, 1))
}
