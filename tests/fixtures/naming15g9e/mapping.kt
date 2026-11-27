open class Mapping<IN, OUT>(val clazz: Class<OUT>, val asOut: (IN) -> OUT, val asIn: (OUT) -> IN) {
    inline fun <reified NEXT> map(crossinline nextOut: (OUT) -> NEXT, crossinline nextIn: (NEXT) -> OUT): Mapping<IN, NEXT> =
        Mapping(NEXT::class.java, { nextOut(asOut(it)) }, { asIn(nextIn(it)) })

    companion object {
        inline operator fun <IN, reified T> invoke(noinline asOut: (IN) -> T, noinline asIn: (T) -> IN) = Mapping(T::class.java, asOut, asIn)
    }
}

fun Throwable.describe(): String = message ?: "none"

object Mappings {
    fun throwable() = Mapping({ throw Exception(it) }, Throwable::describe)
}

class Getter<in IN, out OUT> private constructor(private val getFn: (String, IN) -> List<OUT>) {
    operator fun invoke(name: String, target: IN) = getFn(name, target)

    companion object {
        operator fun <IN, OUT> invoke(getFn: (String, IN) -> List<OUT>): Getter<IN, OUT> = Getter(getFn)
    }
}

class Spec<T : Any>(val name: String)

inline fun <TARGET : Any, reified T> Spec<TARGET>.composite(crossinline fn: Spec<TARGET>.(TARGET) -> T) =
    Getter<TARGET, T> { _, target -> listOf(fn(target)) }
