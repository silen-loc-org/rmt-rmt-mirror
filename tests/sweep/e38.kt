// A parser-combinator-like result type: a generic sealed Outcome with map and flatMap, a Parser class that
// wraps a function over an index, chains with run and then, and error values with positions, all printed.
sealed class Outcome<out T> {
    data class Success<out T>(val value: T, val rest: Int) : Outcome<T>()
    data class Failure(val expected: String, val at: Int) : Outcome<Nothing>()
}

inline fun <T, R> Outcome<T>.map(f: (T) -> R): Outcome<R> = when (this) {
    is Outcome.Success -> Outcome.Success(f(value), rest)
    is Outcome.Failure -> Outcome.Failure(expected, at)
}

inline fun <T, R> Outcome<T>.flatMap(f: (T, Int) -> Outcome<R>): Outcome<R> = when (this) {
    is Outcome.Success -> f(value, rest)
    is Outcome.Failure -> Outcome.Failure(expected, at)
}

class Parser<T>(private val run: (String, Int) -> Outcome<T>) {
    fun run(input: String): Outcome<T> = run(input, 0)

    fun <R> then(next: (T) -> Parser<R>): Parser<R> = Parser { input, pos ->
        when (val first = run(input, pos)) {
            is Outcome.Success -> next(first.value).run(input, first.rest)
            is Outcome.Failure -> first
        }
    }

    fun <R> mapped(f: (T) -> R): Parser<R> = Parser { input, pos -> run(input, pos).map(f) }

    companion object {
        fun char(c: Char): Parser<Char> = Parser { input, pos ->
            if (pos < input.length && input[pos] == c) Outcome.Success(c, pos + 1)
            else Outcome.Failure("'$c'", pos)
        }

        fun digits(): Parser<Int> = Parser { input, pos ->
            var end = pos
            while (end < input.length && input[end].isDigit()) end++
            if (end == pos) Outcome.Failure("digit", pos)
            else Outcome.Success(input.substring(pos, end).toInt(), end)
        }

        fun <T> pure(value: T): Parser<T> = Parser { _, pos -> Outcome.Success(value, pos) }
    }
}

fun pairOf(): Parser<Pair<Int, Int>> =
    Parser.digits().then { a ->
        Parser.char(',').then { _ ->
            Parser.digits().then { b -> Parser.pure(a to b) }
        }
    }

fun <T> show(o: Outcome<T>): String = when (o) {
    is Outcome.Success -> "ok ${o.value} rest=${o.rest}"
    is Outcome.Failure -> "expected ${o.expected} at ${o.at}"
}

fun main() {
    val inputs = listOf("12,34", "7,x", "abc", "5,6rest", "")
    for (s in inputs) {
        println("'$s' -> ${show(pairOf().run(s))}")
    }
    val doubled = Parser.digits().mapped { it * 2 }
    println(show(doubled.run("21")))
    println(show(Parser.char('q').run("qq")))
    val chained = Parser.char('x').then { Parser.digits() }
    println(show(chained.run("x908")))
    println(show(chained.run("y908")))
    val o: Outcome<Int> = Outcome.Success(3, 1)
    println(show(o.map { it + 1 }))
    println(show(o.flatMap { v, r -> Outcome.Success(v * 10, r + 1) }))
    val bad: Outcome<Int> = Outcome.Failure("number", 4)
    println(show(bad.map { it * 100 }))
    println(show(bad.flatMap { v, _ -> Outcome.Success(v, 0) }))
    println(Outcome.Failure("a", 1) == Outcome.Failure("a", 1))
}
