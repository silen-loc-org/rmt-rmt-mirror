interface S {
    fun go(): Int
}

fun pre(): S {
    var c = 0
    val s = object : S {
        override fun go(): Int {
            return run { ++c }
        }
    }
    return s
}

fun post(): S {
    var c = 0
    val s = object : S {
        override fun go(): Int {
            return run { c++ }
        }
    }
    return s
}

fun plusEq(): S {
    var c = 0
    val s = object : S {
        override fun go(): Int {
            return run { c += 2; c }
        }
    }
    return s
}

fun dec(): S {
    var c = 5
    val s = object : S {
        override fun go(): Int {
            return run { c-- }
        }
    }
    return s
}

fun letInc(): S {
    var c = 0
    val s = object : S {
        override fun go(): Int {
            return let { ++c }
        }
    }
    return s
}

fun repeatInc(): S {
    var c = 0
    val s = object : S {
        override fun go(): Int {
            repeat(2) { ++c }
            return c
        }
    }
    return s
}

fun lambdaControl(): () -> Int {
    var c = 0
    return { run { ++c } }
}

fun main() {
    println(pre().go())
    println(post().go())
    println(plusEq().go())
    println(dec().go())
    println(letInc().go())
    println(repeatInc().go())
    println(lambdaControl()())
}
