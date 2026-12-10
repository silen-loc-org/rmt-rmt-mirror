// Row 15u39j: an extension whose receiver is a supertype (`Outcome<T>`) of a generic subclass (`Good<T>`):
// `Good(listOf(1, 2))` is `Good<List<Int>>`, so the extension's `T` is `List<Int>`. A nested class of a
// non-generic class is constructed with its qualified name (`Outer.Box(..)`).
sealed class Outcome<out T>

data class Good<T>(val value: T) : Outcome<T>()

fun <T, R> Outcome<T>.map(f: (T) -> R): Outcome<R> = when (this) {
    is Good -> Good(f(value))
}

class Outer {
    class Box<U>(val value: U)
}

fun main() {
    println(Good(listOf(1, 2)).map { it.size })
    val box = Outer.Box(listOf(3))
    println(box.value.size)
}
