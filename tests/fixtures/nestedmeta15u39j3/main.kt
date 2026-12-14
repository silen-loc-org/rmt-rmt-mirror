// Row 15u39j3: a nested (not inner) class of a generic class: its own `T` is `TP#1` in the metadata, after the outer `T`
// (c21's `Outcome.Good<T>`), and its Signature names only its own `T`.
sealed class Outcome<out T> {
    data class Good<T>(val value: T) : Outcome<T>()
}

fun main() {
    println(Outcome.Good(3).value)
}
