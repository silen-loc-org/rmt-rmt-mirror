class Stack {
    private var head = 3
    fun iter(): Iterator<Int> = object : Iterator<Int> {
        private var cur = head
        override fun hasNext() = cur > 0
        override fun next() = cur--
    }
}

class Stack2 {
    private var head = 3
    fun iter(): Iterator<Int> = object : Iterator<Int> {
        private var cur = head
        override fun hasNext() = cur > 0 && head > 0
        override fun next() = cur--
    }
}

class Box<T>(private var head: T?) {
    fun iter(): Iterator<T> = object : Iterator<T> {
        private var cur: T? = head
        override fun hasNext() = cur != null
        override fun next(): T {
            val n = cur ?: throw NoSuchElementException()
            cur = null
            return n
        }
    }
}

class Mix {
    private var head = 3
    fun make(x: Int): Iterator<Int> = object : Iterator<Int> {
        private var cur = head + x
        override fun hasNext() = cur > 0
        override fun next() = cur--
    }
}

class Mix2 {
    private var head = 3
    fun make(x: Int): Iterator<Int> = object : Iterator<Int> {
        private var cur = x
        private var last = head
        override fun hasNext() = cur > 0
        override fun next() = cur--
    }
}

class Counter {
    private var base = 5
    fun make(): Iterator<Int> = object : Iterator<Int> {
        private var cur = 0
        init {
            cur = base + 2
        }
        override fun hasNext() = cur > 0
        override fun next() = cur--
    }
}

class Ctx {
    private var head = 3
    private fun bump(): Int = head + 1
    fun make(): Iterator<Int> = object : Iterator<Int> {
        override fun hasNext() = bump() > 0 && head > 0
        override fun next(): Int {
            head--
            return bump()
        }
    }
}

fun drain(it: Iterator<Int>): String {
    val sb = StringBuilder()
    while (it.hasNext()) sb.append(it.next()).append(' ')
    return sb.toString()
}

fun main() {
    println(drain(Stack().iter()))
    println(drain(Stack2().iter()))
    println(drain(Mix().make(2)))
    println(drain(Mix2().make(2)))
    println(drain(Counter().make()))
    val ctx = Ctx().make()
    println(ctx.hasNext())
    println(ctx.next())
    val boxed = Box("a").iter()
    println(boxed.hasNext())
    println(boxed.next())
    println(boxed.hasNext())
}
