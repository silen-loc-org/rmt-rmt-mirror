package q

class Spec<T : Any, V>(
    val name: String,
    val get: (String, T) -> List<V>,
    val set: (String, List<V>, T) -> T
) {
    fun required(name: String): Spec<T, V> = this
}

inline fun <T : Any, reified V> Spec<T, String>.composite(
    crossinline getFn: Spec<T, String>.(T) -> V,
    crossinline setFn: V.(T) -> T
) = Spec(
    V::class.java.name,
    { _, target: T -> listOf(getFn(target)) },
    { _, values: List<V>, target: T -> values.fold(target) { msg, next: V -> next.setFn(msg) } })
    .required(V::class.java.name)

fun main() {
    val spec = Spec<String, String>("s", { _, t -> listOf(t) }, { _, _, t -> t })
    println(spec.name)
}
