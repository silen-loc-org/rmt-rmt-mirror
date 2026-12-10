// Sealed Result type with generic default methods on an interface, map and flatMap, and a fold.
sealed interface Outcome<out T> {
    data class Ok<out T>(val value: T) : Outcome<T>
    data class Err(val reason: String) : Outcome<Nothing>
}

fun <T, R> Outcome<T>.map(f: (T) -> R): Outcome<R> = when (this) {
    is Outcome.Ok -> Outcome.Ok(f(value))
    is Outcome.Err -> this
}

fun <T, R> Outcome<T>.flatMap(f: (T) -> Outcome<R>): Outcome<R> = when (this) {
    is Outcome.Ok -> f(value)
    is Outcome.Err -> this
}

fun <T> Outcome<T>.getOr(default: T): T = if (this is Outcome.Ok) value else default

interface Validator<T> {
    fun validate(input: T): Outcome<T>

    fun validateAll(inputs: List<T>): Outcome<List<T>> {
        val out = ArrayList<T>()
        for (i in inputs) {
            when (val r = validate(i)) {
                is Outcome.Ok -> out.add(r.value)
                is Outcome.Err -> return r
            }
        }
        return Outcome.Ok(out)
    }

    fun and(next: Validator<T>): Validator<T> {
        val first = this
        return object : Validator<T> {
            override fun validate(input: T): Outcome<T> = first.validate(input).flatMap { next.validate(it) }
        }
    }
}

object PositiveInt : Validator<Int> {
    override fun validate(input: Int): Outcome<Int> =
        if (input > 0) Outcome.Ok(input) else Outcome.Err("not positive: $input")
}

object SmallInt : Validator<Int> {
    override fun validate(input: Int): Outcome<Int> =
        if (input < 100) Outcome.Ok(input) else Outcome.Err("too big: $input")
}

fun parseAge(text: String): Outcome<Int> {
    val n = text.toIntOrNull() ?: return Outcome.Err("not a number: '$text'")
    return Outcome.Ok(n)
}

fun main() {
    val checker = PositiveInt.and(SmallInt)
    for (v in listOf(5, -3, 250)) {
        println(checker.validate(v))
    }
    println(checker.validateAll(listOf(1, 2, 3)))
    println(checker.validateAll(listOf(1, 0, 3)))

    val parsed = listOf("42", "x7", "-1").map { parseAge(it) }
    parsed.forEach { r ->
        val shown = r.map { it * 2 }
        println("${shown.getOr(-1)} / $shown")
    }

    val chained = parseAge("17").flatMap { PositiveInt.validate(it) }.map { "age $it" }
    println(chained)
    val failed = parseAge("abc").map { it + 1 }
    println(failed)

    val values = listOf(parseAge("3"), parseAge("oops"), parseAge("9"))
    val okSum = values.sumOf { it.getOr(0) }
    println("okSum=$okSum")
    val errors = values.filterIsInstance<Outcome.Err>().map { it.reason }
    println(errors)
    val asText = values.fold("") { acc, o -> acc + (if (o is Outcome.Ok) "+" else "-") }
    println(asText)
    println(Outcome.Ok("a") == Outcome.Ok("a"))
    println(Outcome.Err("x").hashCode() == Outcome.Err("x").hashCode())
}
