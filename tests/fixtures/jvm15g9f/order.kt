package p

import java.io.ByteArrayInputStream
import java.io.InputStream

class Shape(val code: Int, val label: String, var flag: Boolean) {
    var a: Int = 1
    constructor(code: Int) : this(code, "x", false)
    var b: String = ""
    val c: Int get() = code + 1
    constructor(code: Long, d: String) : this(code.toInt(), d, true)
    fun f(): Int = a
    val e: Int = 2
}

data class Point(val x: Int, val y: Int) : Comparable<Point> {
    override fun compareTo(other: Point): Int = x - other.x

    companion object {
        @JvmStatic
        fun of(text: String): Point = Point(text.length, 0)
    }
}

class Traces private constructor(private val map: Map<String, Int>) {
    fun size(): Int = map.size

    companion object {
        private fun get(): (String) -> Int = { it.length }
        private fun set(): (Int) -> String = { it.toString() }
        private val pair = get() to set()
        fun make(extra: Map<String, Int>): Traces = Traces(build().map + extra)
        private fun build(): Traces = Traces(mapOf(pair.second(1) to 1))
    }
}

class Router<R, S>(private val copy: (List<Comparable<R>>) -> S, private val wrap: ((R) -> String) -> (R) -> String) {
    fun run(items: List<Comparable<R>>): S = copy(items)
    fun map(f: (R) -> String): (R) -> String = wrap(f)
}

fun streams(slow: Boolean, err: InputStream?, input: InputStream?): InputStream =
    when {
        slow -> err
        else -> input
    } ?: ByteArrayInputStream(ByteArray(0))

fun captures(a: Int, b: String, c: Long): () -> String = {
    val g = { a + b.length }
    "$c" + g()
}

class Failed(
    val items: List<String>,
    message: String = items.joinToString { "<$it>" }
) : Exception(message) {
    constructor(vararg items: String, message: String = items.joinToString { "[$it]" }) : this(items.asList(), message)
}

fun defaulted(items: List<String>, message: String = items.joinToString { "($it)" }): String = message

fun plain(items: List<String>): String = items.joinToString { "{$it}" }
