// Increments of a shared `var` inside inlined lambdas (rows 15r44g3b, 15r44g3b2): an inlined `run` in a top-level
// function, a non-inline lambda whose body is an inlined `run`, and `let`, `run` and `repeat` lambdas in a member of
// an anonymous object that hoist the captured cell.
interface S {
    fun go(): Int
}

fun topRun(): Int {
    var c = 0
    return run { ++c } + run { c++ } + c
}

fun lambdaControl(): () -> Int {
    var c = 0
    return { run { ++c } }
}

fun objectLet(): S {
    var c = 0
    val s = object : S {
        override fun go(): Int {
            return let { ++c } + c
        }
    }
    return s
}

fun objectRun(): S {
    var c = 5
    val s = object : S {
        override fun go(): Int {
            return run { c-- } + run { c += 2; c }
        }
    }
    return s
}

fun objectRepeat(): S {
    var c = 0
    val s = object : S {
        override fun go(): Int {
            repeat(2) { ++c }
            return c
        }
    }
    return s
}

fun main() {
    println(topRun())
    println(lambdaControl()())
    println(objectLet().go())
    println(objectRun().go())
    println(objectRepeat().go())
}
