package demo

import java.util.regex.Pattern
import kotlin.properties.ReadOnlyProperty
import kotlin.reflect.KProperty

// 1. Parameterized enums: instance fields before entries, generic field/ctor Signature, metadata,
// private top-level `access$` bridge, and unused `_` lambda parameter (`<unused var>`, omitted from LVT).
private fun Tone.tag(): String = "[${name}]"

enum class Tone(val code: String) {
    Warm("w"),
    Cool("c")
}

enum class Formatter(private val fn: (String, Tone) -> String) {
    Bracket({ text, tone -> "${tone.tag()}$text" }),
    Plain({ text, _ -> text });

    operator fun invoke(text: String, tone: Tone): String = fn(text, tone)
}

// 2. Data class with enum field (`if_acmpeq` in `equals`) + lambda after data members +
// interface `Any.toString()` (`invokevirtual java/lang/Object.toString`) + named `when` subject LVT.
interface Named {
    fun label(): String
}

class NamedImpl(private val text: String) : Named {
    override fun label(): String = text
}

sealed class Outcome
class Ok(val v: String) : Outcome()
class Err(val msg: String) : Outcome()

data class Entry(private val tone: Tone, private val named: Named) {
    fun run(src: () -> Outcome): () -> String = when (val res = src()) {
        is Ok -> { { res.v } }
        is Err -> { { res.msg } }
    }

    override fun toString(): String = named.toString()
}

// 3. `try` expression branch supertype `checkcast`
fun safeRun(flag: Boolean): Outcome = try {
    if (flag) Ok("good") else throw IllegalStateException("bad")
} catch (e: IllegalStateException) {
    Err(e.message ?: "err")
}

// 4. Companion `private const val` `@NotNull`, `Type::Flexible` private field without `@Nullable`,
// first-use `access$get*$cp` order, and constant string template folding.
class Parser {
    companion object {
        private const val PREFIX = "W/"
        private val first: Pattern = Pattern.compile("^($PREFIX)a")
        private val second: Pattern = Pattern.compile("^($PREFIX)b")

        fun matchB(s: String): Boolean = second.matcher(s).matches()
        fun matchA(s: String): Boolean = first.matcher(s).matches()
    }
}

// 5. Generic anonymous objects with `Capture::Receiver` signatures, `@JvmName` `EnclosingMethod`,
// shared anonymous `$lambda$N`, typealias SAM constructor `abbreviated`, inherited `$default`
// supertype `checkcast` + return type, and `as` generic type-parameter cast message + `getValue` flags.
typealias Prop<OUT> = ReadOnlyProperty<Any?, OUT>

interface Box<in IN, out OUT> {
    val label: String
}

interface BiDiBox<IN, OUT> : Box<IN, OUT>

interface Builder<IN, OUT> {
    fun make(name: String, tag: String = "d"): Box<IN, OUT>
}

interface Spec<R, O> {
    fun a(): Prop<R>
    fun b(x: O): Prop<R>
}

@JvmName("named")
fun <IN : Any, OUT, L : Builder<IN, OUT>> L.of() =
    object : Spec<Box<IN, OUT>, OUT> {
        override fun a() = Prop { _, p -> this@of.make(p.name) }
        override fun b(x: OUT) = Prop { _, p -> this@of.make(p.name) }
    }

open class BoxImpl<IN, OUT>(override val label: String) : Box<IN, OUT>

class BiDiBoxImpl<IN, OUT>(label: String) : BoxImpl<IN, OUT>(label), BiDiBox<IN, OUT>

open class BaseSpec<OUT> {
    open fun of(name: String, tag: String = "x"): Box<String, OUT> = BoxImpl(name + tag)
}

open class SubSpec<OUT> : BaseSpec<OUT>(), ReadOnlyProperty<SubSpec<*>, BiDiBox<String, OUT>> {
    override fun of(name: String, tag: String): BiDiBox<String, OUT> = BiDiBoxImpl(name + tag)

    @Suppress("UNCHECKED_CAST")
    override fun getValue(thisRef: SubSpec<*>, property: KProperty<*>) = thisRef.of(property.name) as BiDiBox<String, OUT>
}

// 6. Anonymous object inherited interface default bridge before `invoke(Object)` bridge
interface CloseableFn : (String) -> String {
    fun close() {}
}

fun ((String) -> String).asCloseable(): CloseableFn = object : CloseableFn {
    override fun invoke(p1: String): String = this@asCloseable(p1)
}

fun main() {
    println(Formatter.Bracket("hi", Tone.Warm))
    println(Formatter.Plain("hi", Tone.Cool))
    val n = NamedImpl("n")
    val e = Entry(Tone.Warm, n)
    println(e == Entry(Tone.Warm, n))
    println(e.run { safeRun(true) }())
    println(Parser.matchB("W/b"))
    println(Parser.matchA("W/a"))
    println({ s: String -> s }.asCloseable()("ok"))
}
