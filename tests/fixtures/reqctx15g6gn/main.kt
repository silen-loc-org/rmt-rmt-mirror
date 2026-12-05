interface Injector<in IN, in OUT> {
    operator fun <R : OUT> invoke(value: IN, target: R): R

    fun <R : OUT> inject(value: IN, target: R): R = invoke(value, target)
}

interface Extractor<in IN, out OUT> : (IN) -> OUT {
    override operator fun invoke(target: IN): OUT

    fun extract(target: IN): OUT = invoke(target)
}

interface Store<OUT> : Injector<OUT, Msg>, Extractor<Msg, OUT>

open class Msg(val text: String)

class Lens {
    operator fun invoke(target: Msg): String = target.text
    operator fun <R : Msg> invoke(value: String, target: R): R = target
}

@Deprecated("old")
class Contexts(id: String? = null) : Store<String> {
    private val values = HashMap<String, String>()
    private val lens = Lens()

    override fun invoke(target: Msg): String =
        values[lens(target)] ?: error("No context")

    override fun <R : Msg> invoke(value: String, target: R): R {
        values[value] = value
        return lens(value, target)
    }
}

@Suppress("DEPRECATION")
fun main() {
    val c = Contexts()
    println(c.inject("a", Msg("b")).text)
    println(c.extract(Msg("a")))
}

interface Inj<in IN, in OUT> {
    operator fun <R : OUT> invoke(value: IN, target: R): R
}

class Holder(private val lens: Inj<String, Msg>) {
    fun <R : Msg> go(v: String, t: R): R {
        return lens(v, t)
    }

    fun <R : Msg> go2(v: String, t: R): R = lens(v, t)
}
