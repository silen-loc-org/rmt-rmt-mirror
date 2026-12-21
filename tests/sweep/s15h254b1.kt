@JvmInline
value class Tag(val s: String)

@JvmInline
value class Qty(val n: Int)

fun takeInt(f: (Result<Int>) -> Int): Int = f(Result.success(4))

fun takeFailed(f: (Result<Int>) -> Int): Int = f(Result.failure(IllegalStateException("x")))

fun takeNullable(f: (Result<Int>?) -> Int): Int = f(Result.success(5))

fun takeTag(f: (Tag) -> Int): Int = f(Tag("abc"))

fun takeTagRet(f: (Tag) -> Tag): String = f(Tag("abc")).s

fun takeQty(f: (Qty) -> Qty): Int = f(Qty(7)).n

fun mk(f: (Int) -> Result<Int>): Int = f(3).getOrDefault(0)

fun main() {
    println(takeInt { it.getOrDefault(0) })
    println(takeFailed { it.getOrDefault(9) })
    println(takeNullable { it?.getOrDefault(0) ?: -1 })
    println(takeTag { it.s.length })
    println(takeTagRet { Tag(it.s + "d") })
    println(takeQty { Qty(it.n * 2) })
    println(mk { Result.success(it + 1) })
    println(takeInt { r -> r.map { it * 3 }.getOrDefault(0) })
}
