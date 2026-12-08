package p

class Spec<T : Any, V>(val name: String)

class Get<T, V> private constructor(private val f: (String, T) -> List<V>) {
    fun get(name: String, target: T): List<V> = f(name, target)

    companion object {
        operator fun <T, V> invoke(f: (String, T) -> List<V>): Get<T, V> = Get(f)
    }
}

class Lens<T : Any, V>(val name: String, val get: Get<T, V>)

inline fun <T : Any, reified V> Spec<T, String>.composite(crossinline fn: Spec<T, String>.(T) -> V) =
    Lens<T, V>(V::class.java.name, Get { _, target -> listOf(fn(target)) })
