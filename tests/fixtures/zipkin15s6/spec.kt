package q

interface Builder<T : Any, V> {
    fun required(name: String, doc: String? = null): Lens<T, V>
}

open class Lens<T : Any, V>(val name: String, val get: (String, T) -> List<V>)

class BiLens<T : Any, V>(name: String, get: (String, T) -> List<V>, val set: (String, List<V>, T) -> T) :
    Lens<T, V>(name, get)

open class Spec<T : Any, V>(val location: String) {
    fun <W> lens(get: (String, T) -> List<W>): Lens<T, W> = Lens(location, get)
}

open class BiSpec<T : Any, V>(
    location: String,
    val get: (String, T) -> List<V>,
    val set: (String, List<V>, T) -> T
) : Spec<T, V>(location), Builder<T, V> {
    override fun required(name: String, doc: String?): BiLens<T, V> = BiLens(name, get, set)
}

object Header : BiSpec<String, String>("header", { _, t -> listOf(t) }, { _, _, t -> t })

inline fun <T : Any, reified V> BiSpec<T, String>.composite(
    crossinline getFn: BiSpec<T, String>.(T) -> V,
    crossinline setFn: V.(T) -> T
) = BiSpec(
    V::class.java.name,
    getter { _, target: T -> listOf(getFn(target)) },
    setter<T, V> { _, values, target -> values.fold(target) { msg, next: V -> next.setFn(msg) } })
    .required(V::class.java.name)

fun <T, V> getter(f: (String, T) -> List<V>): (String, T) -> List<V> = f

fun <T, V> setter(f: (String, List<V>, T) -> T): (String, List<V>, T) -> T = f
