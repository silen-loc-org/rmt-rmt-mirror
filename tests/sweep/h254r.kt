import kotlin.math.abs

data class Money(val cents: Long) : Comparable<Money> {
    operator fun plus(o: Money) = Money(cents + o.cents)
    operator fun minus(o: Money) = Money(cents - o.cents)
    operator fun times(k: Int) = Money(cents * k)
    operator fun unaryMinus() = Money(-cents)
    override fun compareTo(other: Money): Int = cents.compareTo(other.cents)

    override fun toString(): String {
        val sign = if (cents < 0) "-" else ""
        val frac = (abs(cents) % 100).toString().padStart(2, '0')
        return "$sign\$${abs(cents) / 100}.$frac"
    }
}

sealed class Expr {
    data class Lit(val m: Money) : Expr()
    data class Add(val l: Expr, val r: Expr) : Expr()
    data class Scale(val k: Int, val e: Expr) : Expr()
    data class Neg(val e: Expr) : Expr()
    data class Sum(val items: List<Expr>) : Expr()
}

fun eval(e: Expr): Money = when (e) {
    is Expr.Lit -> e.m
    is Expr.Add -> eval(e.l) + eval(e.r)
    is Expr.Scale -> eval(e.e) * e.k
    is Expr.Neg -> -eval(e.e)
    is Expr.Sum -> e.items.fold(Money(0)) { acc, x -> acc + eval(x) }
}

fun depth(e: Expr): Int = when (e) {
    is Expr.Lit -> 1
    is Expr.Add -> 1 + maxOf(depth(e.l), depth(e.r))
    is Expr.Scale -> 1 + depth(e.e)
    is Expr.Neg -> 1 + depth(e.e)
    is Expr.Sum -> 1 + (e.items.maxOfOrNull { depth(it) } ?: 0)
}

fun parseMoney(tok: String): Money {
    val parts = tok.split('.')
    val whole = parts[0].toLong()
    val cents = parts.getOrElse(1) { "0" }.padEnd(2, '0').take(2).toLong()
    return Money(whole * 100 + if (whole < 0) -cents else cents)
}

fun parseRpn(src: String): Expr {
    val stack = ArrayDeque<Expr>()
    for (tok in src.split(' ').filter { it.isNotEmpty() }) {
        when {
            tok == "+" -> {
                val b = stack.removeLast()
                val a = stack.removeLast()
                stack.addLast(Expr.Add(a, b))
            }
            tok == "neg" -> stack.addLast(Expr.Neg(stack.removeLast()))
            tok.startsWith("x") -> {
                val k = tok.drop(1).toInt()
                stack.addLast(Expr.Scale(k, stack.removeLast()))
            }
            tok.startsWith("sum") -> {
                val n = tok.drop(3).toInt()
                val items = (1..n).map { stack.removeLast() }.reversed()
                stack.addLast(Expr.Sum(items))
            }
            else -> stack.addLast(Expr.Lit(parseMoney(tok)))
        }
    }
    return stack.single()
}

fun budgetStatus(total: Money, limit: Money): String = when {
    total > limit -> "over by ${total - limit}"
    total == limit -> "exact"
    else -> "under by ${limit - total}"
}

fun main() {
    val exprs = listOf(
        "12.50 3 x2 +",
        "1.05 2.5 + neg",
        "4 sum3",
        "0.07 x3 0.01 +",
        "10 20 30 sum3 x2",
        "5.5 neg x4 +",
    )
    for (src in exprs) {
        val e = parseRpn(src)
        println("${src.padEnd(20)} = ${eval(e)} depth=${depth(e)}")
    }

    val a = Money(1234)
    val b = Money(-56)
    println(a + b)
    println(b * 3)
    println(-a)
    println((a > b) to (a == Money(1234)))
    println(listOf(a, b, Money(0)).sorted())
    println(listOf(a, b).maxOrNull())
    println(budgetStatus(a, Money(1000)))
    println(budgetStatus(Money(500), Money(500)))
    println(budgetStatus(b, Money(0)))

    val total = exprs.map { eval(parseRpn(it)) }.fold(Money(0)) { acc, m -> acc + m }
    println("grand=$total")
    println(Expr.Scale(2, Expr.Lit(Money(7))) == Expr.Scale(2, Expr.Lit(Money(7))))
    println(Expr.Neg(Expr.Lit(Money(1))).copy(e = Expr.Lit(Money(9))))
    println(parseMoney("3") to parseMoney("0.5") to parseMoney("-2.25"))
}
