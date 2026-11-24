class Mapping<IN, OUT>(val outFn: (IN) -> OUT, val inFn: (OUT) -> IN) {
    @JvmName("asIn")
    operator fun invoke(out: OUT): IN = inFn(out)

    @JvmName("asOut")
    operator fun invoke(asIn: IN): OUT = outFn(asIn)
}

class Box<OUT>(val value: OUT) {
    fun <NEXT> map(f: (OUT) -> NEXT, g: (NEXT) -> OUT): Box<NEXT> = Box(f(value))
}

fun <IN, NEXT> Box<IN>.map(mapping: Mapping<IN, NEXT>) = map(mapping::invoke, mapping::invoke)

class Maker {
    companion object {
        @JvmName("create")
        operator fun invoke(s: String, extra: String? = null): String = extra ?: s
    }
}

interface BaseSpec<IN, OUT>
interface MultiSpec<IN, OUT> : BaseSpec<IN, List<OUT>>

interface Injector<in IN, in OUT> {
    operator fun <R : OUT> invoke(value: IN, target: R): R
    infix fun <R : OUT> of(value: IN): (R) -> R = { invoke(value, it) }
}

fun main() {
    val m = Mapping<String, String>({ "$it!" }, { it })
    val b = Box("hi").map(m)
    println(b.value)
    println(Maker("ok"))
}
