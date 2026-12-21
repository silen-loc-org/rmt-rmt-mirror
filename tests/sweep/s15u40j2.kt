// Private constructors with defaults called from their companion, and secondary constructors that delegate with
// omitted arguments to a primary constructor with defaults (rows 15u40j1, 15u40j2, 15u40j6).
@JvmInline
value class Tag(val x: Int)

class Acc private constructor(val a: Int, val b: Int = 10, val s: String = "s") {
    constructor(text: String) : this(text.length, 2)

    companion object {
        fun one() = Acc(1)
        fun all() = Acc(3, 4, "t")
        fun fromText() = Acc("hello")
    }

    fun show() = "$a/$b/$s"
}

class Marked private constructor(val t: Tag, val n: Long = 5L) {
    companion object {
        fun make() = Marked(Tag(9))
        fun twice() = Marked(Tag(1), 2L)
    }

    fun show() = "${t.x}/$n"
}

class Pair2(val a: Int, val b: Int = 3, val c: String = "c") {
    constructor(s: String) : this(s.length, 1)
    constructor(x: Long) : this(x.toInt())

    fun show() = "$a $b $c"
}

class Pair3(val t: Tag, val b: Int = 3, val c: String = "c") {
    constructor(s: String) : this(Tag(s.length), 1)

    fun show() = "${t.x} $b $c"
}

fun main() {
    println(Acc.one().show())
    println(Acc.all().show())
    println(Acc.fromText().show())
    println(Marked.make().show())
    println(Marked.twice().show())
    println(Pair2("abc").show())
    println(Pair2(7L).show())
    println(Pair3("xy").show())
}
