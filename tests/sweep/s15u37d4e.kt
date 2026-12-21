// Local classes in `for` and `while` bodies, in a `try` body and a `catch` block, and in a `when` branch: each
// class with a member function, a class that reads a loop value through its constructor, and a class named
// the same in a loop and in a `when` branch (the first one wins the name in the function).
fun pick(flag: Int): Int {
    var total = 0
    for (i in 1..3) {
        class Step(val n: Int) {
            fun twice(): Int = n * 2
        }
        total += Step(i).twice()
    }
    var w = flag
    while (w > 0) {
        class Down(val n: Int) {
            fun next(): Int = n - 1
        }
        total += Down(w).next()
        w = Down(w).next()
    }
    var d = 0
    do {
        class Again(val n: Int) {
            fun value(): Int = n + 7
        }
        total += Again(d).value()
        d++
    } while (d < 2)
    try {
        class Risky(val n: Int) {
            fun value(): Int = n + 100
        }
        total += Risky(flag).value()
    } catch (e: Exception) {
        class Fallback(val n: Int) {
            fun value(): Int = n + 200
        }
        total += Fallback(flag).value()
    }
    when (flag) {
        0 -> total += 1
        else -> {
            class Branch(val n: Int) {
                fun value(): Int = n + 300
            }
            total += Branch(flag).value()
        }
    }
    return total
}

fun main() {
    println(pick(0))
    println(pick(2))
    println(pick(5))
}
