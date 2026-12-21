// Row 15h254e: the element type of an `iterator { }` builder is inferred from its yields, as `sequence { }` does.
// Also: a captured `String` read in a loop and a `StringBuilder` var spilled across yields (the reload casts).
fun words(): Iterator<String> = iterator { yield("a"); yield("b") }

fun chunks(src: String): Sequence<String> = sequence {
    var cur = StringBuilder()
    for (ch in src) {
        if (ch == ' ') {
            yield(cur.toString())
            cur = StringBuilder()
        } else {
            cur.append(ch)
        }
    }
    yield(cur.toString())
}

fun main() {
    val it2 = iterator { yield("a"); yield("b") }
    println(it2.next() + " " + it2.next())
    val it3 = iterator {
        yield(1)
        yield(2)
    }
    println(it3.next() + it3.next())
    val it4 = iterator { yield("x"); yield("y") }
    val w = words()
    println(it4.next() + w.next() + w.next() + it4.next())
    val s = sequence { yield("p"); yield("q") }
    println(s.first() + s.last())
    println(chunks("ab cd e").toList())
}
